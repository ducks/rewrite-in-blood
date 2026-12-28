    fn ranks(mut samples: Vec<u64>) -> Vec<u64> {
        if samples.is_empty() {
            return vec![];
        }
        samples.sort_unstable();
        [50, 95, 99]
            .map(|p| samples[(samples.len() * p - 1) / 100])
            .to_vec()
    }
