/// XORs `data` with the RC4 keystream of `key`, which both encrypts and decrypts.
///
/// An empty key leaves the data unchanged.
pub(crate) fn rc4(key: &[u8], data: &[u8]) -> Vec<u8> {
    if key.is_empty() {
        return data.to_vec();
    }
    let mut state: [u8; 256] = std::array::from_fn(|index| index as u8);
    let mut j = 0u8;
    for index in 0..256usize {
        j = j
            .wrapping_add(state[index])
            .wrapping_add(key[index % key.len()]);
        state.swap(index, usize::from(j));
    }
    let mut i = 0u8;
    j = 0;
    data.iter()
        .map(|byte| {
            i = i.wrapping_add(1);
            j = j.wrapping_add(state[usize::from(i)]);
            state.swap(usize::from(i), usize::from(j));
            let pad = state[usize::from(state[usize::from(i)].wrapping_add(state[usize::from(j)]))];
            byte ^ pad
        })
        .collect()
}

#[cfg(test)]
#[path = "rc4.test.rs"]
mod tests;
