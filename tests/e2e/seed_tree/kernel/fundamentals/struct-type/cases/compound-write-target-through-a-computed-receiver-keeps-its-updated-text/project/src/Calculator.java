class Label { String value; }
class Calculator { static String summarize() { Label label = new Label(); label.value = "ship"; select(label).value += "ping"; return label.value; } static Label select(Label label) { return label; } }
