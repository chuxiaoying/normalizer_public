class Stop extends RuntimeException {}
class Guard {
    static boolean check() { throw new Stop(); }
    static boolean allowed(boolean left) {
        try {
            return left || check();
        } catch (Stop ignored) {
            return false;
        }
    }
}
