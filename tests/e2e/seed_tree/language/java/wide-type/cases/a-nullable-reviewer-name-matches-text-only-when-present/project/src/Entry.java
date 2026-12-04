import normalizer.intrinsics.N;

class Entry {
    static boolean read(@N.Nullable String reviewer) {
        if (reviewer instanceof String name) return true;
        return false;
    }
}
