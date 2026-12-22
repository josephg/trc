macro_rules! maker { ($n:ident $k:expr) => { macro_rules! $n { ($e:expr) => { $e + $k } } } }
maker!(made_a 10);
