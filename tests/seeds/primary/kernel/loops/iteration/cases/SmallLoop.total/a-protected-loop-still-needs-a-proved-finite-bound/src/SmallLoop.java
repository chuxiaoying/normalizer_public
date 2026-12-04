class AbortLoop extends RuntimeException {}
class SmallLoop {
    static int total(boolean enabled, int before) {
        int value = before;
        try {
            while (enabled) { value = value + 1; }
            return value;
        } catch (AbortLoop ignored) {
            return value;
        }
    }
}
