class Algebra {
    static boolean holds(boolean p, boolean q, boolean r, boolean g) {
        return ((p & !q) | (!p & q)) != ((r & !g) | (!r & g));
    }
}
