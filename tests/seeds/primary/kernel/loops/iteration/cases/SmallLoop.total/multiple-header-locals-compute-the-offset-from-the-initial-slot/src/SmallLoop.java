class SmallLoop {
    static int total(boolean priority) {
        int preparation = priority ? 4 : 1;
        int total = 0;
        for (int slot = 1, base = slot + preparation; slot < 8; slot += 3) {
            total += slot + base;
        }
        return total;
    }
}
