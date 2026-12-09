import normalizer.intrinsics.N;

class TrimmedChoice {
    static int classify(@N.Nullable String code) {
        return switch (N.trim(code)) {
            case null -> 3;
            default -> 5;
        };
    }
}
