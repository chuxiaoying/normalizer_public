class Tools {
    static int change(int value) { return value + 100; }
}
class Local {
    int change(int value) { return value + 1; }
}
class Worker {
    private final Local Tools;
    Worker(Local tools) { this.Tools = tools; }
    int apply(int value) { return Tools.change(value); }
}
class Calculator {
    static int summarize(int value) {
        return new Worker(new Local()).apply(value);
    }
}
