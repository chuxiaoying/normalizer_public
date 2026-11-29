class AbortLoop extends RuntimeException {}
class SmallLoop {
    static int total(boolean enabled, int before) {
        int value = before;
        try {
            while (enabled) { value = before + 1; throw new AbortLoop(); }
            return value;
        } catch (AbortLoop ignored) {
            return value;
        }
    }
}
