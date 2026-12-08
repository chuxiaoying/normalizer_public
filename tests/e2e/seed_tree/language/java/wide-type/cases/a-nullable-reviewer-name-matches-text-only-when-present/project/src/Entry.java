import normalizer.intrinsics.N;

class Entry {
    static boolean read(@N.Nullable String reviewer) {
        Object candidate = reviewer;
        if (candidate instanceof String name) return true;
        return false;
    }
}
