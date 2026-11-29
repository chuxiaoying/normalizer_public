class Algebra {
    static boolean holds(int x, int y, int z) {
        return x*x+y*y+z*z+2*x*y-2*x*z-2*y*z-x-y+z < 0;
    }
}
