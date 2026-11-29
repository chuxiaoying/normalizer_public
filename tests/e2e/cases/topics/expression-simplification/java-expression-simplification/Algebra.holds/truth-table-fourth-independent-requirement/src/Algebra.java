class Algebra {
    static boolean holds(boolean p, boolean q, boolean r, boolean g) {
        boolean byPairs = (p & q) | (p & r) | (q & r);
        return g & (byPairs != (p & (q | r)));
    }
}
