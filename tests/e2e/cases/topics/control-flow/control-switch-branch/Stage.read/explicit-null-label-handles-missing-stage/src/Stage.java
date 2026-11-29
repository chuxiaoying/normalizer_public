import normalizer.intrinsics.N;

class Stage {
    static int read(@N.Nullable String mode) {
        return switch (mode) {
            case null -> -1;
            default -> 0;
        };
    }
}
