//! The files that a crate is made from and into.
use crate::{
    drive::{Job, Stop},
    glob::*,
    image, inside, load, madetext, memory, opts, project, realstd, shared, system,
};

/// The text of the first file, in its place among the tables, and its length.
pub(super) fn read(job: &Job, at: image::Free) -> Result<(memory::Stretch, usize, image::Free), Stop> {
    let (input, room) = (&job.o.input[..], load::MADE + madetext::TEXT);
    let fails = |e: String| {
        opts::error(&format!("{input}: {e}"), "");
        Stop::Failed
    };
    if let Some(old) = job.prev.as_deref() {
        return read_among_others(job, old).map_err(fails);
    }
    let r = match &job.given {
        Some(l) => Ok(memory::copied(l[input], at.text, room)),
        None => match realstd::text_of(input) {
            None => memory::map_file(input, at.text, room),
            Some(t) => t.map(|t| memory::copied(t, at.text, room)),
        },
    };
    r.map(|(src, len)| (src, len, at)).map_err(|e| fails(e.to_string()))
}
/// The same in a project: among the text of all, straight from the file.
fn read_among_others(job: &Job, old: &G) -> Result<(memory::Stretch, usize, image::Free), String> {
    let path = project::real(job.env, &job.o.input);
    let mut f = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let len = f.metadata().map_err(|e| e.to_string())?.len() as usize;
    let at = guard(|| image::Free {
        text: shared::take_text(len + load::PAD),
        toks: shared::take_tokens(job.win.no, len + load::PAD),
    })
    .map_err(|e| e.msg)?;
    let to = old.src.room(at.text, len);
    // One that gets shorter meanwhile is like one that is changed: the next build sees that.
    std::io::Read::read_exact(&mut f, to).map_err(|e| e.to_string())?;
    Ok((old.src.memory(), len, at))
}

/// Removes a file. While it is open its memory stays, and to give that back takes
/// a third of the time that writing takes: a thread does it meanwhile, if the new file has `n` bytes and that is much.
fn remove(path: &str, n: usize) {
    let old = if cfg!(target_os = "linux") && n > 1 << 20 {
        std::fs::File::open(path).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(path);
    if let Some(f) = old {
        memory::aside(move || drop(f));
    }
}

/// Writes all files that were asked for. `lib`: the image of a library, `bin`: the program.
pub(super) fn outputs(g: &G, o: &opts::Opts, lib: &mut [u8], bin: &[u8]) -> Result<(), Stop> {
    // Somebody may have asked whether something holds, and taken that for a no.
    if crate::limits::full().is_some() {
        crate::limits::tell();
        return Err(Stop::Failed);
    }
    if !o.dep.is_empty() {
        if let Err(e) = std::fs::write(&o.dep, load::dep_info(g, &o.about)) {
            opts::error(&format!("error writing dependencies to `{}`: {e}", o.dep), "");
            return Err(Stop::Failed);
        }
        opts::wrote(&o.dep, "dep-info");
    }
    if !o.dir.is_empty() && std::fs::create_dir_all(&o.dir).is_err() {
        opts::error("failed to find or create the directory specified by `--out-dir`", "");
        return Err(Stop::Failed);
    }
    // `autocfg`, with which build scripts try what the compiler can, asks for this, only to see whether it fails.
    if !o.ll.is_empty() {
        written(&o.ll, "llvm-ir", std::fs::write(&o.ll, "; derust does not use LLVM and has no such code.\n"))?;
    }
    // An image of the library has its time in it all the same: else each program would read all of it.
    let plain = o.repro && !inside();
    if !o.rmeta.is_empty() {
        // Where a file takes the place of another one, ext4 begins to write it to the disk at once: that took up to a
        // second while others wrote, more than all of the compilation.
        if !image::special(&o.rmeta) {
            let _ = std::fs::remove_file(&o.rmeta);
        }
        let r = if o.lib {
            image::write(&o.rmeta, lib, plain)
        } else {
            std::fs::write(&o.rmeta, "")
        };
        written(&o.rmeta, "metadata", r)?;
    }
    if !o.rlib.is_empty() {
        written(&o.rlib, "link", write_library(o, lib, plain))?;
        for file in &o.absent {
            std::fs::write(file, opts::NOT_MADE).map_err(|e| {
                opts::error(&format!("cannot write `{file}`: {e}"), "");
                Stop::Failed
            })?;
        }
    }
    if !o.bin.is_empty() {
        written(&o.bin, "link", write_program(&o.bin, bin))?;
    }
    Ok(())
}
/// Tells of a file that was to be written: that it is there, or what went wrong.
fn written(file: &str, what: &str, r: std::io::Result<()>) -> Result<(), Stop> {
    match r {
        Ok(()) => {
            opts::wrote(file, what);
            Ok(())
        }
        Err(e) => {
            opts::error(&format!("cannot write `{file}`: {e}"), "");
            Err(Stop::Failed)
        }
    }
}
/// The same as the one with the metadata, if there is that.
fn write_library(o: &opts::Opts, lib: &mut [u8], plain: bool) -> std::io::Result<()> {
    if !image::special(&o.rlib) {
        let _ = std::fs::remove_file(&o.rlib);
        if !o.rmeta.is_empty() && std::fs::hard_link(&o.rmeta, &o.rlib).is_ok() {
            return Ok(());
        }
    }
    image::write(&o.rlib, lib, plain)
}
fn write_program(file: &str, bytes: &[u8]) -> std::io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    if image::special(file) {
        return std::fs::write(file, bytes);
    }
    remove(file, bytes.len());
    let mut options = std::fs::OpenOptions::new();
    let mut f = options.write(true).create_new(true).mode(0o755).open(file)?;
    system::write_all(&mut f, bytes)
}
