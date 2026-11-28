import normalizer.intrinsics.N;

class CanonicalFailure {
    static int validate(int code, @N.Nullable String message) {
        if (code == 0) throw new RuntimeException(message);
        return code;
    }
}
