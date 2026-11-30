interface Parent {
    int other();
}

interface Rule extends Parent {
    private static int shift(int value) {
        return value;
    }
}

interface Local {
    int shift(int value);
}

class Value implements Local {
    public int shift(int value) {
        return value;
    }
}

class Calculator {
    static int summarize(int value) {
        int result = Rule.shift(value);
        Local Rule = new Value();
        return result;
    }
}
