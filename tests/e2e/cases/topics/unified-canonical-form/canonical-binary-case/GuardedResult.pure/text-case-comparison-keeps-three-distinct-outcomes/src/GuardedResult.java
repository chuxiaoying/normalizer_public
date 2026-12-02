class GuardedResult {
    static boolean pure(boolean rush, boolean approved) {
        String text = rush ? "queue" : approved ? "ready" : "hold";
        return text == "ready";
    }
}
