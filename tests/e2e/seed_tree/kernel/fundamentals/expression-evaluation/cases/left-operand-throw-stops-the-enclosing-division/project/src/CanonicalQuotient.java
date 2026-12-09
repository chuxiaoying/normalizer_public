class CanonicalQuotient {
    static int guarded(boolean fail) {
        if (fail) return (5 / 0) / rejectOnRight();
        return 7;
    }

    private static int rejectOnRight() {
        throw new IllegalStateException("right operand evaluated");
    }
}
