class HelloWorld {
    static long addOne() {
        return choose(true) + choose(false);
    }
    static long choose(boolean useWide) {
        var chosen = useWide ? 4294967296L : 5;
        return chosen;
    }
}
