# psi's variables per spec family
NV="watermark,setVer,known,myVer"
AV="localTotal,reportedUp,childAcc,flushing,myEpoch,invalEpoch,ownerAcc,watermark,triggered,appliedTs,tsSent,tsAcc,-unaltered"
VV="$AV,tsSeenBypassing"
PV="local,sentRev,sentVal,acc,triggered,trigCount,trigTotal,rootMsgs,fatal,dups,mmSeen"
vars_of() { case $1 in MCNotify*) echo $NV;; MCPlanned) echo $PV;; MCGivenValve|MCValveSlack) echo $VV;; *) echo $AV;; esac; }
