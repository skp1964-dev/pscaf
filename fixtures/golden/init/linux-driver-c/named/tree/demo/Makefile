obj-m := my_mod.o

KDIR ?= /opt/kernel
PWD := $(shell pwd)

all:
	$(MAKE) -C $(KDIR) M=$(PWD) modules

clean:
	$(MAKE) -C $(KDIR) M=$(PWD) clean

load:
	sudo insmod my_mod.ko

unload:
	sudo rmmod my_mod
