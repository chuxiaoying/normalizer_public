class UnfilledOrder extends RuntimeException {
    final int payload;
    UnfilledOrder(int payload) { this.payload = payload; }
}
class Guarded {
    static int read(boolean partial) {
        try {
            if (partial) throw new UnfilledOrder(7);
            return 3;
        } catch (UnfilledOrder failure) {
            return 2 * failure.payload;
        }
    }
}
