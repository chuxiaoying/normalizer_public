class Algebra {
    static boolean holds(int x, int y) {
        int t = x - 5;
        return 2*t*t*t*t + 3*(y+2)*(y+2) == 4;
    }
}
