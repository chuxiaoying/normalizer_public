class Calculator {
    static int summarize() { return Sub.active(); }
}

class Parent {
    static final int value;
    static { value = 19; }
}

class Sub extends Parent {
    static {
        if (true) throw new IllegalStateException();
    }
    static int active() { return 7; }
}
