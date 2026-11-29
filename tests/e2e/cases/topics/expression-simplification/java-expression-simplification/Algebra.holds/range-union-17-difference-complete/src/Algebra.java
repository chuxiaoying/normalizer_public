class Algebra {
    static boolean holds(int x, int y, boolean promo) {
        return (promo)
            | (x - y < 0)
            | (x - y > 16)
            | (x - y == 6)
            | (x - y == 10)
            | (x - y == 14)
            | (x - y == 9)
            | (x - y == 3)
            | (x - y == 7)
            | (x - y == 0)
            | (x - y == 1)
            | (x - y == 11)
            | (x - y == 8)
            | (x - y == 2)
            | (x - y == 15)
            | (x - y == 5)
            | (x - y == 4)
            | (x - y == 12)
            | (x - y == 13)
            | (x - y == 16);
    }
}
