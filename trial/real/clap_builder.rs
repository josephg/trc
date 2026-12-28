use clap_builder::{builder::PossibleValuesParser, Arg, ArgAction, ArgGroup, Command, value_parser};
fn cmd() -> Command {
    Command::new("prog").version("1.2").about("Does things").arg(Arg::new("v").short('v').long("verbose").action(ArgAction::Count).help("More words"))
        .arg(Arg::new("n").short('n').long("num").value_parser(value_parser!(u16).range(3..100)).default_value("7").help("A number")).arg(Arg::new("mode").long("mode").value_parser(PossibleValuesParser::new(["fast", "slow"])))
        .arg(Arg::new("files").num_args(0..).trailing_var_arg(true)).arg(Arg::new("a").long("aa").action(ArgAction::SetTrue).conflicts_with("b")).arg(Arg::new("b").long("bb").action(ArgAction::SetTrue)).group(ArgGroup::new("g").args(["a", "b"]))
        .subcommand(Command::new("sub").about("A part").arg(Arg::new("x").required(true)))
}
fn main() {
    println!("{}", cmd().render_help()); println!("{}", cmd().render_long_help());
    for l in [&["-vvv", "-n", "9", "f1", "f2"][..], &["--num=200"], &["--mode", "fats"], &["--aa", "--bb"], &["sub"], &["sub", "q"], &["--verbos"], &["-n"], &["--version"], &["--mode=slow", "--aa"]] {
        match cmd().try_get_matches_from([&["prog"], l].concat()) {
            Ok(m) => println!("{l:?}: {} {:?} {:?} {:?} {} {:?}", m.get_count("v"), m.get_one::<u16>("n"), m.get_one::<String>("mode"), m.get_many::<String>("files").map(|f| f.collect::<Vec<_>>()), m.get_flag("a"), m.subcommand().map(|s| (s.0, s.1.get_one::<String>("x")))),
            Err(e) => println!("{l:?}: {:?} {}", e.kind(), e.render()),
        }
    }
}
