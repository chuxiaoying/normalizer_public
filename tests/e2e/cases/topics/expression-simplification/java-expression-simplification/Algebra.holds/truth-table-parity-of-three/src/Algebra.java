class Algebra {
    static boolean holds(boolean p, boolean q, boolean r) {
        return (p & !q & !r) | (!p & q & !r) | (!p & !q & r) | (p & q & r);
    }
}
