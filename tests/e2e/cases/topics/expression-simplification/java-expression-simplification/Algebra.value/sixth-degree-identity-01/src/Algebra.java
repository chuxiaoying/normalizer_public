class Algebra {
    static int value(int x, int z) {
        return (x + z) * (x - z) * ((x + z) * (x - z)) * ((x + z) * (x - z)) - (x * x - z * z) * (x * x - z * z) * (x * x - z * z);
    }
}
