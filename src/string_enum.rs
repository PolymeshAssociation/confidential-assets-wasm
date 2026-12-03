//! `string_enum!`: an enum of names that JavaScript sees as strings, declared once.

/// `'A' | 'B' | 'C'`: the TypeScript union of the names, as a `&'static str` constant expression.
macro_rules! ts_string_union {
    ($first:ident $(, $rest:ident)* $(,)?) => {
        concat!("'", stringify!($first), "'" $(, " | '", stringify!($rest), "'")*)
    };
}

/// An enum whose variants JavaScript sees as their names, and everything that lists them, from one
/// declaration:
/// - the enum, with its variants' docs;
/// - `ALL`, every variant in declaration order, and `as_str`, the variant's name; `Display` writes
///   the name;
/// - `TYPESCRIPT`, the `.d.ts` declaration `export type $ts = 'A' | 'B' | ...;`, documented with
///   the given text and a list of the variants with their docs, which the `.d.ts` gets as a
///   `typescript_custom_section`.
///
/// Each variant needs a one-line doc: it is the variant's entry in the TypeScript list. The enum
/// must derive `Clone` and `Copy`: `as_str` takes it by value, and `Display` calls it on `&self`.
macro_rules! string_enum {
    (
        $(#[$meta:meta])*
        $vis:vis enum $name:ident {
            $( #[doc = $doc:literal] $variant:ident ),+ $(,)?
        }
        typescript $ts:ident = $ts_doc:literal;
    ) => {
        $(#[$meta])*
        $vis enum $name {
            $( #[doc = $doc] $variant, )+
        }

        impl $name {
            #[doc = concat!(
                "Every variant, in declaration order. The TypeScript `", stringify!($ts),
                "` union lists the same names."
            )]
            // An enum whose variants are only ever produced, such as a leg role, never lists them.
            #[allow(dead_code)]
            pub const ALL: [$name; [$(stringify!($variant)),+].len()] = [$(Self::$variant),+];

            #[doc = concat!("The variant's name: the `", stringify!($ts), "` JavaScript sees.")]
            pub fn as_str(self) -> &'static str {
                match self {
                    $( Self::$variant => stringify!($variant), )+
                }
            }

            #[doc = concat!("The `.d.ts` declaration of the `", stringify!($ts), "` union.")]
            // rustc doesn't count the read in the `typescript_custom_section` below, so for an enum
            // private to the crate this would be dead code but for the tests.
            #[allow(dead_code)]
            pub const TYPESCRIPT: &'static str = concat!(
                "/**\n * ", $ts_doc, "\n *\n",
                $( " * - `", stringify!($variant), "`:", $doc, "\n", )+
                " */\nexport type ", stringify!($ts), " = ",
                ts_string_union!($($variant),+), ";\n"
            );
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.write_str(self.as_str())
            }
        }

        const _: () = {
            #[::wasm_bindgen::prelude::wasm_bindgen(typescript_custom_section)]
            const TYPESCRIPT: &str = $name::TYPESCRIPT;
        };
    };
}

#[cfg(test)]
mod tests {
    string_enum! {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        enum Colour {
            /// The colour of blood.
            Red,
            /// The colour of grass.
            Green,
        }
        typescript ColourName = "A colour.";
    }

    #[test]
    fn one_declaration_gives_all_names_and_typescript() {
        assert_eq!(Colour::ALL, [Colour::Red, Colour::Green]);
        assert_eq!(Colour::Green.as_str(), "Green");
        assert_eq!(Colour::Red.to_string(), "Red");
        assert_eq!(
            Colour::TYPESCRIPT,
            "/**\n * A colour.\n *\n * - `Red`: The colour of blood.\n * - `Green`: The colour of \
             grass.\n */\nexport type ColourName = 'Red' | 'Green';\n"
        );
    }
}
