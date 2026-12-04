interface SelectedView {
    int add(int value);
}

class InstanceEntry {
    static final SelectedView INSTANCE = new SelectedView();
}
