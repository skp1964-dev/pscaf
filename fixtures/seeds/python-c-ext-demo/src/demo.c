#include <Python.h>

static PyObject *py_hello(PyObject *self, PyObject *args) {
    return PyLong_FromLong(42);
}

static PyMethodDef methods[] = {
    {"hello", py_hello, METH_NOARGS, "Return 42"},
    {NULL, NULL, 0, NULL}
};

static struct PyModuleDef module = {
    PyModuleDef_HEAD_INIT,
    "demo",
    NULL,
    -1,
    methods
};

PyMODINIT_FUNC PyInit_demo(void) {
    return PyModule_Create(&module);
}
