class RefChild {
    int units;
}

class RefParent {
    RefChild child;
}

class Calculator {
    static int summarize(RefParent incoming, int units) {
        RefChild child = new RefChild();
        child.units = units;
        incoming.child = child;
        return incoming.child.units;
    }
}
