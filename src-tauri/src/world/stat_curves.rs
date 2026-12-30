//! Real base-stat progression. The game reads the percentage for level-1
//! from a 104-byte row of status_up.dat; the first six rows are curves 0–5.
const ROW: usize = 104;
const LEVELS: usize = 99;
const CURVES: usize = 6;

pub(super) fn read(table: &[u8]) -> Vec<Vec<u8>> {
    if table.len() < CURVES * ROW || table.len() % ROW != 0 { return Vec::new(); }
    let curves: Vec<_> = table.chunks_exact(ROW).take(CURVES).map(|r| r[..LEVELS].to_vec()).collect();
    if curves.iter().any(|c| c[0] != 0 || c[LEVELS - 1] != 100 || c.windows(2).any(|p| p[0] > p[1]) || c.iter().any(|&v| v > 100)) {
        return Vec::new();
    }
    curves
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_complete_monotone_curves_with_real_endpoints_are_used() {
        let mut table = vec![0; ROW * CURVES];
        for row in table.chunks_exact_mut(ROW) {
            for (i, value) in row[..LEVELS].iter_mut().enumerate() { *value = (i * 100 / 98) as u8; }
        }
        let curves = read(&table);
        assert_eq!(curves.len(), CURVES);
        assert_eq!(curves[0][49], 50);
        assert!(read(&table[..table.len()-1]).is_empty());
        table[50] = 15;
        assert!(read(&table).is_empty());
    }
}
