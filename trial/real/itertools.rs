use itertools::{iproduct, izip, Itertools, EitherOrBoth};
fn main() {
    println!("{}", (1..6).join("-")); println!("{:?}", (0..4).permutations(2).collect_vec()); println!("{:?}", (0..5).combinations(3).map(|v| v.iter().sum::<i32>()).collect_vec());
    println!("{:?}", [3, 1, 2, 3, 1].iter().unique().sorted().collect_vec()); println!("{:?}", "aabbbc".chars().dedup_with_count().collect_vec());
    println!("{:?}", (0..10).tuple_windows().map(|(a, b, c)| a * b - c).collect_vec()); println!("{:?}", iproduct!(0..2, "xy".chars()).collect_vec()); println!("{:?}", izip!(0..3, 4..9, "abc".chars()).collect_vec());
    for (k, g) in &[1, 1, 2, 3, 3].iter().chunk_by(|x| **x) { print!("{k}:{} ", g.count()) } println!();
    for c in &(0..7).chunks(3) { print!("{:?} ", c.collect_vec()) } println!(); println!("{:?}", [1, 5, 9].iter().merge([2, 5, 10].iter()).collect_vec());
    println!("{:?}", (0..3).zip_longest(5..10).map(|e| match e { EitherOrBoth::Both(a, b) => a + b, EitherOrBoth::Left(a) => a, EitherOrBoth::Right(b) => -b }).collect_vec());
    println!("{:?} {:?}", [4, 2, 8].iter().minmax(), (1..5).fold_while(0, |a, x| if x < 4 { itertools::FoldWhile::Continue(a + x) } else { itertools::FoldWhile::Done(a) }));
    println!("{:?}", ["b", "a", "bb"].iter().into_group_map_by(|s| s.len()).into_iter().sorted().collect_vec()); println!("{:?} {:?}", (1..4).powerset().count(), Itertools::intersperse(vec!["a", "b"].into_iter(), "+").collect::<String>());
    println!("{:?}", vec![vec![1, 2], vec![3]].into_iter().kmerge().collect_vec()); println!("{:?} {}", [1, 2, 3].iter().all_equal(), (0..4).format_with(", ", |x, f| f(&format_args!("<{x}>")))); println!("{:?}", (0..6).partition_map::<Vec<_>, Vec<_>, _, _, _>(|x| if x % 2 == 0 { itertools::Either::Left(x) } else { itertools::Either::Right(-x) }));
}
