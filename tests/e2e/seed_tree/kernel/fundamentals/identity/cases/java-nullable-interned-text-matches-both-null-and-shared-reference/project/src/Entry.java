import normalizer.intrinsics.N;
class Entry {
    @N.Nullable static String select(boolean present) {
        if (present) return "paid";
        return null;
    }
    static boolean run(boolean left, boolean right) {
        return select(left) == select(right);
    }
}
