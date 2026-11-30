class CanonicalQuantity {
    static int band(int code) {
        if (code == -18 || code == -15 || code == -12 || code == -9 || code == -6 || code == -3) return 10;
        if (code == 0 || code == 3 || code == 6 || code == 9 || code == 12 || code == 15) return 20;
        if (code == 1 || code == 4 || code == 7 || code == 10 || code == 13 || code == 16) return 30;
        throw new RuntimeException("unassigned");
    }
}
