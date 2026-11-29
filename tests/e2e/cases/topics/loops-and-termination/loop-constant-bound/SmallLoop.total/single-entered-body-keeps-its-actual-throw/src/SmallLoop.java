class AbortLoop extends RuntimeException {}
class SmallLoop {
    static int total(boolean enabled) {
        while (enabled) { throw new AbortLoop(); }
        return 2;
    }
}
