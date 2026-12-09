import normalizer.intrinsics.N;
class Stage {
    static int read(@N.Nullable String mode) {
        int result = 0;
        switch (mode) {
            case "ready" -> { result = 1; }
            case null, default -> {}
        }
        return result;
    }
}
