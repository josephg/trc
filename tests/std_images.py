#!/usr/bin/env python3
"""tests/std_images.py COMPILER [TEST..] : where the images of the real library go, what happens if many compilers want them or one is killed, and which of them are removed.

TEST: the end of the name of a fn here, such as killed_alone; all without. See `places`, `image`, `locked` and `old` in core/src/realstd.rs."""
import os
import pathlib
import shutil
import signal
import subprocess
import sys
import tempfile
import time

MARK = 'images of the library of Rust, made by derust\n'
PROGRAM = 'fn main() { println!("hello"); } #[test] fn good() {}'
DAY = 24 * 3600
failures = []


def check(good, what):
    if not good:
        failures.append(what)
        print(f'std images: {what}')


class Place:
    """A directory for one case, with the program and a compiler that is not beside its build."""

    def __init__(self, directory, compiler):
        self.original = pathlib.Path(compiler)
        self.path = pathlib.Path(directory)
        self.compiler = self.path / 'derust'
        shutil.copy(compiler, self.compiler)
        (self.path / 'hello.rs').write_text(PROGRAM)

    def start(self, output='hello', options=(), **variables):
        """DERUST_CACHE is empty unless given: then the build that the compiler was copied from does not count, see test_copied."""
        environment = {name: value for name, value in os.environ.items() if name != 'XDG_CACHE_HOME'}
        environment['DERUST_CACHE'] = ''
        environment.update({name: str(value) for name, value in variables.items()})
        command = [self.compiler, *options, 'hello.rs', '-o', output]
        return subprocess.Popen(command, cwd=self.path, env=environment, stderr=subprocess.PIPE, text=True)

    def compile(self, **variables):
        """What it says; the program must be right."""
        process = self.start(**variables)
        said = process.communicate(timeout=120)[1]
        check(process.returncode == 0 and self.run() == 'hello\n', f'no program: {said[:300]}')
        return said

    def run(self, program='hello'):
        return subprocess.run([self.path / program], capture_output=True, text=True).stdout


def images(directory):
    return sorted(path.name for path in directory.glob('derust-std-*')) if directory.exists() else []


def small_image(place):
    """A library with the name of one of the images, which begins as they do."""
    command = [place.compiler, '--crate-type', 'lib', 'hello.rs', '-o', 'libcfg_if']
    done = subprocess.run(command, cwd=place.path, env=dict(os.environ, DERUST_CACHE=str(place.path / 'other')), capture_output=True)
    check(done.returncode == 0, 'no image to try with')
    return place.path / 'libcfg_if'


def pretend(directory, image, age, mark=MARK):
    """A directory with images of another compiler, last used `age` seconds ago."""
    directory.mkdir()
    shutil.copy(image, directory)
    (directory / 'lock').write_text(mark)
    os.utime(directory / 'lock', (time.time() - age,) * 2)
    return directory


def test_places(place):
    """DERUST_CACHE comes first, then the cache of the user, then the directory for temporary files."""
    home, cache, temporary = (place.path / name for name in ('home', 'given', 'temporary'))
    home.mkdir()
    temporary.mkdir()
    said = place.compile(HOME=home, TMPDIR=temporary, DERUST_CACHE=cache)
    check(len(images(cache)) == 1, 'not in DERUST_CACHE')
    check('compiling the library' in said and len(said.splitlines()) == 1, f'this should be one line: {said}')
    check(place.compile(HOME=home, TMPDIR=temporary, DERUST_CACHE=cache) == '', 'it says something the second time')
    user = home / ('Library/Caches' if sys.platform == 'darwin' else '.cache') / 'derust'
    check(not user.exists(), "in the user's cache in spite of DERUST_CACHE")
    place.compile(HOME=home, TMPDIR=temporary)
    check(len(images(user)) == 1, "not in the user's cache")
    if sys.platform != 'darwin':
        place.compile(HOME=home, TMPDIR=temporary, XDG_CACHE_HOME=place.path / 'xdg')
        check(len(images(place.path / 'xdg/derust')) == 1, 'not in XDG_CACHE_HOME')
    check(not images(temporary), 'in the directory for temporary files without need')
    said = place.compile(HOME=home, TMPDIR=temporary, DERUST_CACHE=place.path / 'hello.rs')
    check('cannot write to' in said and len(images(temporary)) == 1, f'a cache that cannot be written: {said}')


def test_together(place):
    """Several compilers with an empty cache: one makes the images, all programs are right."""
    cache = place.path / 'given'
    processes = [place.start(f'hello{i}', DERUST_CACHE=cache) for i in range(4)]
    said = [process.communicate(timeout=120)[1] for process in processes]
    check(all(process.returncode == 0 for process in processes), f'together: {said}')
    check(all(place.run(f'hello{i}') == 'hello\n' for i in range(4)), 'together: a wrong program')
    check(sum('compiling the library' in text for text in said) == 1, f'together: made more than once: {said}')


def test_killed(place):
    """A compiler that is killed while it makes the images leaves nothing that another one takes for finished."""
    cache = place.path / 'given'
    for seconds in 0.1, 0.4, 0.8:
        process = place.start(DERUST_CACHE=cache)
        time.sleep(seconds)
        process.kill()
        process.communicate()
        place.compile(DERUST_CACHE=cache)
        shutil.rmtree(cache)


def stopped_at(place, cache, crate):
    """A compiler and the process that it has called for `crate`, which is stopped, or nothing if that was over too soon."""
    first = place.start(options=['--test'], DERUST_CACHE=cache)
    called = ''
    while first.poll() is None and not called:
        called = subprocess.run(['pgrep', '-P', str(first.pid), '-f', f'crate-name {crate} '], capture_output=True, text=True).stdout
    try:
        time.sleep(0.01)  # it has opened what it stands on
        os.kill(int(called), signal.SIGSTOP)
        return first, int(called)
    except (ValueError, ProcessLookupError):
        first.communicate()
        return None


def test_killed_alone(place):
    """The compiler is killed, but not the one that it has called for a crate: what that still writes must not get among the images of the next one."""
    for crate in 'core', 'std':
        caches = (place.path / f'without-{crate}-{number}' for number in range(20))
        found = next(((cache, *pair) for cache in caches if (pair := stopped_at(place, cache, crate))), None)
        if not found:
            check(False, f'{crate} is made by no process of its own')
            continue
        cache, first, called = found
        first.kill()
        second = place.start(options=['--test'], DERUST_CACHE=cache)
        try:
            second.wait(timeout=2)  # it should wait as long as the other one is there
        except subprocess.TimeoutExpired:
            pass
        os.kill(called, signal.SIGCONT)
        wait_for(called)
        said = second.communicate(timeout=120)[1]
        first.communicate()
        check(second.returncode == 0 and 'damaged' not in said, f'killed at {crate}: {said}')
        check_all_images(place, cache, f'killed at {crate}')


def wait_for(process):
    """Until a process is gone that is not ours."""
    for _ in range(3000):
        try:
            os.kill(process, 0)
        except ProcessLookupError:
            return
        time.sleep(0.01)
    check(False, f'process {process} does not end')


def check_all_images(place, cache, what):
    """With another time an image is read in full before it is used."""
    files = [path for path in cache.glob('*/*') if path.name != 'lock']
    check(sorted(path.name for path in files) == ['libderust_tests', 'libgetopts', 'libstd', 'libtest'], f'{what}: files {files}')
    for path in files:
        os.utime(path, (1, 1))
    process = place.start(options=['--test'], DERUST_CACHE=cache)
    said = process.communicate(timeout=120)[1]
    check(process.returncode == 0 and said == '', f'{what}: {said}')


def test_damaged_below(place):
    """The image that is damaged is not one that the program itself asks for, and what stands on it is there or not."""
    cache = place.path / 'given'
    for gone in [], ['libtest'], ['libderust_tests'], ['libtest', 'libderust_tests']:
        place.start(options=['--test'], DERUST_CACHE=cache).communicate(timeout=120)
        directory = cache / images(cache)[0]
        (directory / 'libgetopts').write_bytes((directory / 'libgetopts').read_bytes()[:50000])
        for name in gone:
            (directory / name).unlink()
        process = place.start(options=['--test'], DERUST_CACHE=cache)
        said = process.communicate(timeout=120)[1]
        check(process.returncode == 0 and 'is damaged' in said, f'below, without {gone}: {said}')
        check_all_images(place, cache, f'below, without {gone}')


def test_library_made_first(place):
    """The first that a compiler makes, after the images themselves, is a library: it notes them by their names, not by those that they had while they were made."""
    (place.path / 'a.rs').write_text('pub fn text() -> &\'static str { "hello" }')
    (place.path / 'hello.rs').write_text('fn main() { println!("{}", a::text()); }')
    for options in ([], ['-O']):
        cache = place.path / f'given{len(options)}'
        environment = dict(os.environ, DERUST_CACHE=str(cache))
        done = subprocess.run([place.compiler, *options, '--crate-type', 'lib', 'a.rs', '-o', 'liba.rlib'], cwd=place.path, env=environment, capture_output=True, text=True)
        check(done.returncode == 0 and b'/libstd.' not in (place.path / 'liba.rlib').read_bytes(), f'the first library with {options}: {done.stderr}')
        for others in ([], ['-O']):
            process = place.start(options=['--edition', '2021', '--extern', f'a={place.path}/liba.rlib', *others], DERUST_CACHE=cache)
            said = process.communicate(timeout=120)[1]
            check(process.returncode == 0 and place.run() == 'hello\n', f'a program with {others} on the first library with {options}: {said}')


def same_but_time(one, other):
    """Are two images the same but for one word, the time of the file?"""
    different = [i for i, (x, y) in enumerate(zip(one, other)) if x != y]
    return len(one) == len(other) and (not different or different[-1] - different[0] < 8)


def test_library_stands_on_gone(place):
    """A library of the user's stands on an image that the program does not ask for, and that is gone or damaged.

    If std itself is made again, too, its code is in another order (several threads make it), and the library has to be compiled again: that is said."""
    cache = place.path / 'given'
    (place.path / 'a.rs').write_text('extern crate proc_macro; pub fn text() -> &\'static str { let _ = proc_macro::is_available(); "hello" }')
    (place.path / 'hello.rs').write_text('fn main() { println!("{}", a::text()); }')
    subprocess.run([place.compiler, '--crate-type', 'lib', 'a.rs', '-o', 'liba.rlib'], cwd=place.path, env=dict(os.environ, DERUST_CACHE=str(cache)), capture_output=True)
    image = next(cache.glob('*/libproc_macro'))
    good = image.read_bytes()

    def build():
        process = place.start(options=['--edition', '2021', '--extern', f'a={place.path}/liba.rlib'], DERUST_CACHE=cache)
        said = process.communicate(timeout=120)[1]
        return process.returncode, said

    def works(what):
        code, said = build()
        check(code == 0 and place.run() == 'hello\n', f'a library on an image that is {what}: {said}')

    works('there')
    # Several times: threads that make it in an order of chance may be lucky once.
    others = {path: path.read_bytes() for path in image.parent.glob('lib*') if path.name in ('librustc_literal_escaper', 'libderust_macros')}
    for _ in range(8):
        image.unlink()
        for path in others:
            path.unlink()
        works('gone')
        check(same_but_time(image.read_bytes(), good), 'an image that is made again has other bytes')
        for path, before in others.items():
            check(not path.exists() or same_but_time(path.read_bytes(), before), f'{path.name} has other bytes when it is made again')
    image.write_bytes(good[:50000])
    works('damaged')
    shutil.rmtree(cache)
    code, said = build()
    check(code == 1 and 'has changed or is missing: compile it again' in said, f'a library on images that are all gone: {said}')


def test_no_room(place):
    """Files may not be long enough: that is said, nothing is left, and with room it works."""
    cache = place.path / 'given'
    limited = f'ulimit -f 40000; exec "{place.compiler}" hello.rs -o hello'
    done = subprocess.run(['bash', '-c', limited], cwd=place.path, env=dict(os.environ, DERUST_CACHE=str(cache)), capture_output=True, text=True)
    check(done.returncode == 1 and 'error: the real core does not compile' in done.stderr, f'no room: {done.stderr}')
    left = [path.name for path in cache.glob('*/*')]
    check(left == ['lock'], f'no room: {left} is left')
    place.compile(DERUST_CACHE=cache)


def test_damaged(place):
    """An image that cannot be used is made again, and with it what stands on it."""
    cache = place.path / 'given'
    place.compile(DERUST_CACHE=cache)
    image = cache / images(cache)[0] / 'libstd'
    good = image.stat().st_size
    for what, content in [('cut', image.read_bytes()[:100000]), ('empty', b''), ('text', b'x' * 100000)]:
        image.write_bytes(content)
        said = place.compile(DERUST_CACHE=cache)
        check('are damaged' in said and 'compiling the library' in said, f'{what}: {said}')
        check(image.stat().st_size > good * 0.9, f'{what}: still damaged')
        check(place.compile(DERUST_CACHE=cache) == '', f'{what}: made more than once')


def test_old(place):
    """Only images of other builds that nobody has used for a day go, and only if nothing else is with them."""
    small_image(place)
    first, cache = place.path / 'first', place.path / 'given'
    place.compile(DERUST_CACHE=first)
    target = images(first)[0].removeprefix('derust-std-')[17:]
    cache.mkdir()

    def make(build, age=2 * DAY, mark=MARK, suffix=''):
        return pretend(cache / f'derust-std-{build}-{target}{suffix}', place.path / 'libcfg_if', age, mark)

    gone = [make('0000000000000001'), make('0000000000000002'), make('0000000000000003', suffix='-O')]
    shutil.copy(place.path / 'libcfg_if', gone[1] / 'libcore.123-4')  # of a compiler that was killed
    (gone[1] / 'libgetopts.123-0.124-0').write_text('')
    (gone[1] / 'libquote.123-1').write_text('')
    shutil.copy(place.path / 'libcfg_if', gone[2] / 'derust-set-0123456789abcdef.img')  # of a program with tests
    (gone[2] / 'derust-set-0123456789abcdef.img.123-4').write_text('')
    stay = [make('1000000000000001', age=DAY / 2), make('1000000000000002'), make('1000000000000003'), make('1000000000000004', mark='x\n')]
    (stay[1] / 'mine.txt').write_text('x')
    (stay[2] / 'libstd').write_text('no image')
    stay += [make('10000000000000zz'), make('1000000000000005', suffix='-other')]
    linked = make('1000000000000006')
    (linked / 'libcfg_if').rename(place.path / 'away')
    (linked / 'libcfg_if').symlink_to(place.path / 'away')
    shutil.copytree(gone[0], place.path / 'real', copy_function=shutil.copy2)
    link = cache / f'derust-std-1000000000000007-{target}'
    link.symlink_to(place.path / 'real')
    before = {path: sorted(entry.name for entry in path.iterdir()) for path in stay + [linked, link]}
    place.compile(DERUST_CACHE=cache)
    check(not any(path.exists() for path in gone), 'old images are still there')
    check(all(path.exists() and sorted(entry.name for entry in path.iterdir()) == names for path, names in before.items()), 'something went that should stay')

    # Use counts, not when they were made.
    lock = cache / images(first)[0] / 'lock'
    os.utime(lock, (time.time() - 2 * DAY,) * 2)
    place.compile(DERUST_CACHE=cache)
    check(time.time() - lock.stat().st_mtime < 60, 'it is not noted that images are used')


def test_many(place):
    """Only the eight directories that were used last stay, whatever they are for, and all that were used in the last ten minutes."""
    image, cache = small_image(place), place.path / 'given'
    targets = ['aarch64-apple-darwin', 'x86_64-unknown-linux-gnu', 'wasm32-wasip1-O']
    cache.mkdir()

    def make(number, minutes):
        return pretend(cache / f'derust-std-{number:016x}-{targets[number % 3]}', image, minutes * 60)

    aged = [make(number, minutes=20 + number) for number in range(12)]
    place.compile(DERUST_CACHE=cache)
    check([path.exists() for path in aged] == [True] * 7 + [False] * 5, f'eight should be left: {images(cache)}')
    check(len(images(cache)) == 8, 'the new one is gone')

    shutil.rmtree(cache)
    cache.mkdir()
    busy = [make(number, minutes=5) for number in range(12)]
    make(100, minutes=20)
    place.compile(DERUST_CACHE=cache)
    check(all(path.exists() for path in busy), 'images went that others may be using')
    check(len(images(cache)) == 13, 'one that nobody uses is still there')


def test_copied(place):
    """A compiler that was copied out of cargo's directory uses that one, as long as it is there."""
    built = place.original.parent
    if not (built / '.cargo-lock').exists():
        return
    home = place.path / 'home'
    home.mkdir()
    environment = {name: value for name, value in os.environ.items() if name not in ('DERUST_CACHE', 'XDG_CACHE_HOME')}
    done = subprocess.run([place.compiler, 'hello.rs', '-o', 'hello'], cwd=place.path, env=dict(environment, HOME=str(home)), capture_output=True, text=True)
    check(done.returncode == 0 and place.run() == 'hello\n', f'no program: {done.stderr[:300]}')
    check(images(built), 'nothing beside the build')
    check(not list(home.iterdir()), "in the user's cache")


TESTS = [test_places, test_copied, test_many, test_together, test_killed, test_killed_alone, test_damaged, test_damaged_below, test_library_made_first, test_library_stands_on_gone, test_no_room, test_old]


def main():
    names = [test.__name__.removeprefix('test_') for test in TESTS]
    chosen = sys.argv[2:] or names
    if len(sys.argv) < 2 or not set(chosen) <= set(names):
        sys.exit(f"{__doc__}\nThere are: {' '.join(names)}")
    compiler = os.path.abspath(sys.argv[1])
    for test in [test for test, name in zip(TESTS, names) if name in chosen]:
        with tempfile.TemporaryDirectory() as directory:
            test(Place(directory, compiler))
    if failures:
        sys.exit(1)
    print('std images: ok')


if __name__ == '__main__':
    main()
