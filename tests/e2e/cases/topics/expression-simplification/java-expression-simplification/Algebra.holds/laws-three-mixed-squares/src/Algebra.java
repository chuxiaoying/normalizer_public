class Algebra {
    static boolean holds(int a, int b, int c) {
        return a*a + 2*b*b + c*c + 2*a*b - 2*b*c <= 0;
    }
}
