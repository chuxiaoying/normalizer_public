class Algebra {
    static boolean holds(boolean p, boolean q, boolean r) {
        return (q & (p | r)) & (p | !r);
    }
}
