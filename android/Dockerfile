# The notfl3/cargo-apk image (Android SDK and NDK) brought up to date:
# its Rust 1.79 and cargo-quad-apk 0.1.4 can't build Firn, which needs a
# newer Rust and a Cargo.lock v4 reader. Built by android/build-apk.sh.
FROM notfl3/cargo-apk
RUN rustup update stable && rustup default stable \
 && rustup target add aarch64-linux-android armv7-linux-androideabi
# cargo-quad-apk says the app handles three kinds of settings changes itself, and this makes
# it all of them: res/values/integers.xml has the number, and why. It has no setting for content
# providers either, so the one in java/rust/mines/Records.java is put in the manifest here.
ADD https://github.com/not-fl3/cargo-quad-apk/archive/d411c8fe1c08339e46d7dc6b40ac04ea5e3a01b6.tar.gz /tmp/quad-apk.tar.gz
RUN mkdir /tmp/quad-apk && cd /tmp/quad-apk \
 && tar xzf /tmp/quad-apk.tar.gz --strip-components=1 \
 && sed -i 's/"orientation|keyboardHidden|screenSize"/"@integer\/handled_changes"/' src/ops/build.rs \
 && grep -q 'configChanges="@integer/handled_changes"' src/ops/build.rs \
 && sed -i 's|^        {services}$|&\n        <provider android:name=".Records" android:authorities="rust.mines.records" android:exported="true" />|' src/ops/build.rs \
 && grep -q 'rust.mines.records' src/ops/build.rs \
 && cargo install --locked --path . --force
# cargo-quad-apk master zips classes.dex into the APK with the zip tool.
RUN pacman -Sy --noconfirm --needed zip && pacman -Scc --noconfirm
