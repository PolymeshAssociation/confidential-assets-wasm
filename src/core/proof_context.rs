//! The DART proof context a proof is built for.

use polymesh_dart::{
    non_relayer_batch_proof_context, relayer_batch_proof_context, FeeAccountStateNullifier,
};

/// The DART proof context a proof is built for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ProofContext {
    /// A proof submitted in its own transaction: the empty context.
    Standalone,
    /// A proof in a transaction `account` signs: `non_relayer_batch_proof_context(account)`.
    Submitter([u8; 32]),
    /// A proof in a relayer batch paid from the fee state with this nullifier:
    /// `relayer_batch_proof_context(nullifier)`.
    Relayer(FeeAccountStateNullifier),
}

impl ProofContext {
    /// The context's bytes, as DART's proof constructors take them.
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Self::Standalone => Vec::new(),
            Self::Submitter(account) => non_relayer_batch_proof_context(account),
            Self::Relayer(nullifier) => relayer_batch_proof_context(nullifier),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use polymesh_dart::PallasA;

    fn nullifier() -> FeeAccountStateNullifier {
        FeeAccountStateNullifier::from_affine(PallasA::default()).expect("the identity point")
    }

    #[test]
    fn standalone_is_empty() {
        assert!(ProofContext::Standalone.bytes().is_empty());
    }

    #[test]
    fn submitter_is_the_non_relayer_context() {
        let account = [7u8; 32];
        assert_eq!(
            ProofContext::Submitter(account).bytes(),
            non_relayer_batch_proof_context(&account)
        );
    }

    #[test]
    fn relayer_is_the_relayer_context() {
        let nullifier = nullifier();
        assert_eq!(
            ProofContext::Relayer(nullifier).bytes(),
            relayer_batch_proof_context(&nullifier)
        );
    }
}
