class Stage {
    static int stop() { throw new IllegalArgumentException("dispatch stopped"); }
    static int read() {
        switch (stop()) {
            case 1: return 10;
            default: return 20;
        }
    }
}
