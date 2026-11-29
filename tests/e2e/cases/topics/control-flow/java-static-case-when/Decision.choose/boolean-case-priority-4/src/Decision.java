class Decision {
    static int choose(boolean p, boolean q, boolean r, boolean g) {
        return (p ? 11 : (q ? 23 : ((r || g) ? 11 : 37)));
    }
}
