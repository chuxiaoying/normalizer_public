class Guard {
    static boolean allowed(boolean enabled, boolean manual, boolean approved, int value) {
        return !(!enabled || (manual && approved)) || 10 / value <= 0 || (!enabled || (manual && approved));
    }
}
