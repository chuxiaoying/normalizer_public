class Algebra {
    static boolean holds(boolean g, boolean p, boolean q, boolean r) {
        return p && q || !(p) && r || q && r && g;
    }
}
