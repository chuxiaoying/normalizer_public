class Algebra {
    static boolean holds(int x, boolean promo) {
        return (promo)
            | (x < 0)
            | (x > 16)
            | (x == 6)
            | (x == 10)
            | (x == 14)
            | (x == 9)
            | (x == 3)
            | (x == 7)
            | (x == 0)
            | (x == 1)
            | (x == 11)
            | (x == 8)
            | (x == 2)
            | (x == 15)
            | (x == 5)
            | (x == 4)
            | (x == 12)
            | (x == 13)
            | (x == 16);
    }
}
