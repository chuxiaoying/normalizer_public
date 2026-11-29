class Algebra {
    static boolean holds(boolean p, boolean q, boolean r) {
        boolean result = (!p & q) | (!p & r) | (q & r);
        return result != (!p & (q | r));
    }
}
