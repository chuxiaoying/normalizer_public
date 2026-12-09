import normalizer.intrinsics.N;

class Stage {
    static int read(@N.Nullable String mode) {
        return switch (mode) {
            case "ready" -> 1;
            case null, default -> 0;
        };
    }
}
