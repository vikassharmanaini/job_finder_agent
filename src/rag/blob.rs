pub fn vec_f32_to_blob(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

pub fn blob_to_vec_f32(b: Option<&[u8]>) -> Vec<f32> {
    let Some(raw) = b else {
        return vec![];
    };
    raw.chunks_exact(4)
        .map(|c| f32::from_le_bytes(c.try_into().unwrap()))
        .collect()
}
