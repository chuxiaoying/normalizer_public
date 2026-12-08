import normalizer.intrinsics.N;

class Entry {
    static @N.Nullable String select(boolean present) {
        if (present) return "paid";
        return null;
    }
    static boolean run(boolean present) {
        return select(present) == null;
    }
}
