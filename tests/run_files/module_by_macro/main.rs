// A file that a macro names is read late: what macros in it are given has attributes, too, and these are before an `=>`.
pub mod cfg {
    #[doc(inline)]
    pub use crate::switch;
    #[macro_export]
    macro_rules! switch {
        ({ $($tt:tt)* }) => {{ $crate::switch! { $($tt)* } }};
        (_ => { $($output:tt)* }) => { $($output)* };
        ($cond:path => $output:tt $($( $rest:tt )+)?) => {
            $cond! { if { $crate::switch! { _ => $output } } else { $( $crate::switch! { $($rest)+ } )? } }
        };
        (#[cfg($cfg:meta)] => $output:tt $($( $rest:tt )+)?) => {
            #[cfg($cfg)]
            $crate::switch! { _ => $output }
            $( #[cfg(not($cfg))] $crate::switch! { $($rest)+ } )?
        };
    }
}
mod time {
    crate::cfg::switch! {
        #[cfg(windows)] => { use std::time; }
        _ => { mod fallback; pub use fallback::unset; }
    }
}
fn main() { println!("{}", time::unset()); }
