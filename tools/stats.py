#!/usr/bin/env python3
"""How sure is a difference between two timings? For bench/runtime/run.py and others.

A change of the source moves code, and where code lies changes its speed, by some percent for the compiler and by up
to a third for a small loop. Runs of one build do not show that, however many there are. So a program is built in
several layouts, and what is compared is

    the median of the runs of each layout, then the mean over the layouts.

`compare` gives the ratio of two sides and its 95 % interval. The layouts are the sample, not the runs.
"""
import math
import statistics

# Student's t for 95 %, two-sided, by degrees of freedom.
T95 = [12.71, 4.30, 3.18, 2.78, 2.57, 2.45, 2.36, 2.31, 2.26, 2.23, 2.20, 2.18, 2.16, 2.14, 2.13]


def student_t(freedom):
    if freedom < 1:
        return T95[0]
    return T95[int(freedom) - 1] if freedom <= len(T95) else 2.0


def log_layouts(runs_by_layout):
    """One logarithm for each layout. The logarithm turns ratios into differences."""
    return [math.log(statistics.median(runs)) for runs in runs_by_layout]


def value(runs_by_layout):
    """The typical time: the median within a layout, the (geometric) mean over layouts."""
    return math.exp(statistics.mean(log_layouts(runs_by_layout)))


class Ratio:
    """`log` is the logarithm of the ratio, `error` its standard error (None if a side has a single layout)."""

    def __init__(self, log, error=None, freedom=0):
        self.log = log
        self.error = error
        self.freedom = freedom

    @property
    def ratio(self):
        return math.exp(self.log)

    def interval(self):
        reach = student_t(self.freedom) * self.error
        return math.exp(self.log - reach), math.exp(self.log + reach)

    def resolved(self):
        """Is the interval clear of `no difference`?"""
        if self.error is None:
            return False
        low, high = self.interval()
        return low > 1 or high < 1

    def __str__(self):
        change = f"{100 * (self.ratio - 1):+.1f} %"
        if self.error is None:
            return f"{change} (one layout, unresolved)"
        low, high = (100 * (x - 1) for x in self.interval())
        return f"{change} ({low:+.1f} to {high:+.1f}{'' if self.resolved() else ', unresolved'})"


def compare(new, old):
    """The ratio new / old. Each side is a list of layouts, each a list of runs. (Welch's interval)"""
    a, b = log_layouts(new), log_layouts(old)
    log = statistics.mean(a) - statistics.mean(b)
    if len(a) < 2 or len(b) < 2:
        return Ratio(log)
    va, vb = statistics.variance(a) / len(a), statistics.variance(b) / len(b)
    if va + vb == 0:
        return Ratio(log, 0.0, len(a) + len(b) - 2)
    freedom = (va + vb) ** 2 / (va ** 2 / (len(a) - 1) + vb ** 2 / (len(b) - 1))
    return Ratio(log, math.sqrt(va + vb), freedom)


def mean_ratio(ratios):
    """The geometric mean of the ratios of several programs. It says something about just these programs."""
    log = statistics.mean(r.log for r in ratios)
    if any(r.error is None for r in ratios):
        return Ratio(log)
    error = math.sqrt(sum(r.error ** 2 for r in ratios)) / len(ratios)
    return Ratio(log, error, min(r.freedom for r in ratios))


def test():
    same = [[100, 101], [102, 103], [98, 99], [100, 102]]
    faster = [[80, 81], [82, 83], [78, 79], [80, 82]]
    assert not compare(same, same).resolved()
    assert compare(faster, same).resolved()
    assert 0.79 < compare(faster, same).ratio < 0.81
    assert not compare([[80, 80, 80]], [[100, 100, 100]]).resolved()
    assert mean_ratio([compare(faster, same), compare(same, same)]).ratio < 0.91
    print("stats: ok")


if __name__ == "__main__":
    test()
