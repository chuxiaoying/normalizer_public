class Calculator {
    static int summarize() { return Sub.value; }
}

class Parent {
    static final int value;
    static { value = 19; }
}

class Sub extends Parent {
    static final int value = 7;
    static {
        if (true) throw new IllegalStateException();
    }
}
