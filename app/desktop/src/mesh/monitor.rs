use super::*;
#[cfg(any(test, target_arch = "wasm32"))]
impl super::bake::Recorder {
    // A neutral two-way monitor when Windows has no matching model.
    pub(super) fn monitor(&mut self) {
        use Finish::*;
        self.box_rings(
            &[
                (-78., 0.03, 0.01),
                (-78., 44., 5.),
                (-76., 47., 7.),
                (-73., 48., 8.),
                (73., 48., 8.),
                (76., 47., 7.),
                (78., 44., 5.),
                (78., 0.03, 0.01),
            ],
            Port,
        );
        for (y, r) in [(-27., 39.), (42., 21.)] {
            let profile = [
                (1., 47.6),
                (1., 49.),
                (0.966, 50.6),
                (0.926, 51.),
                (0.88, 50.5),
                (0.776, 52.4),
                (0.68, 51.8),
                (0.56, 49.3),
                (0.32, 48.4),
                (0.27, 50.7),
                (0.16, 53.1),
                (0., 53.9),
            ];
            for (lo, hi, mat) in [
                (0, 2, Dial),
                (2, 4, Satin),
                (4, 6, Hole),
                (6, 8, Chrome),
                (8, 11, Dial),
            ] {
                self.patch(48, hi - lo, mat, &|u, v| {
                    let (q, z) = profile[lo + ((hi - lo) as f32 * v + 0.5) as usize];
                    V(cos(u * TAU) * r * q, y + sin(u * TAU) * r * q, z)
                })
            }
        }
    }
}
