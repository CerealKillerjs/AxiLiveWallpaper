//! Compares the numbers with those of the original JavaScript (see fixtures/make.mjs).
#[path = "../src/wave/look.rs"]
#[allow(dead_code)]
mod look;
#[path = "../src/wave/spline.rs"]
mod spline;

fn floats<const N: usize, T>(bytes: &[u8], read: fn([u8; N]) -> T) -> Vec<T> {
    bytes.as_chunks::<N>().0.iter().map(|b| read(*b)).collect()
}

fn max_error(ours: &[f64], original: &[f64]) -> f64 {
    assert_eq!(ours.len(), original.len());
    ours.iter()
        .zip(original)
        .map(|(a, b)| (a - b).abs())
        .fold(0.0, f64::max)
}

#[test]
fn heights_match() {
    let original = floats(include_bytes!("fixtures/heights.bin"), f32::from_le_bytes);
    let mut spline = spline::Spline::new();
    let mut out = [0.0; spline::WIDTH * spline::HEIGHT];
    let mut ours = vec![];
    for frame in 0..40 {
        let time = if frame == 39 { 5000.25 } else { frame as f64 * 0.35 };
        spline.write(time, &mut out);
        if [0, 20, 39].contains(&frame) {
            ours.extend(out.iter().step_by(23).map(|v| *v as f64));
        }
    }
    let original: Vec<f64> = original.into_iter().map(f64::from).collect();
    let error = max_error(&ours, &original);
    println!("heights: {error:e}");
    // The field reaches ±0.1 and one pixel on a 4K screen is 0.0009.
    assert!(error < 1e-6, "{error}");
}

#[test]
fn colours_and_entrance_match() {
    let original = floats(include_bytes!("fixtures/looks.bin"), f64::from_le_bytes);
    let mut ours = vec![];
    for month in 1..=12 {
        for environment in 0..look::ENVIRONMENTS.len() {
            for hour in [0.0, 3.99, 4.0, 4.5, 6.0, 12.0, 15.99, 16.0, 18.0, 19.25, 20.0, 23.98] {
                let look = look::Look {
                    month,
                    environment,
                    particles: false,
                    fps: 60,
                };
                let s = look::shade(&look, hour);
                ours.extend(s.start);
                ours.extend(s.end);
                ours.extend(s.dir);
                ours.extend([s.t_min, s.t_span, s.brightness, s.fresnel_scale]);
            }
        }
    }
    for step in 0..=60 {
        let (fade, reveal) = look::entrance(step as f64 * 50.0);
        ours.extend([fade, reveal]);
    }
    let error = max_error(&ours, &original);
    assert!(error < 1e-12, "{error}");
}

#[test]
fn sparks_match() {
    let original = floats(include_bytes!("fixtures/sparks.bin"), f32::from_le_bytes);
    let ours: Vec<f64> = look::sparks().concat().into_iter().map(f64::from).collect();
    let original: Vec<f64> = original.into_iter().map(f64::from).collect();
    assert!(max_error(&ours, &original) < 1e-7);
}

#[test]
#[ignore = "measures time; run with --release -- --ignored --nocapture"]
fn time_per_frame() {
    let mut spline = spline::Spline::new();
    let mut out = [0.0; spline::WIDTH * spline::HEIGHT];
    let start = std::time::Instant::now();
    for frame in 0..6000 {
        spline.write(std::hint::black_box(frame as f64 / 60.0), &mut out);
        std::hint::black_box(&out);
    }
    println!("{:?} per frame", start.elapsed() / 6000);
}
